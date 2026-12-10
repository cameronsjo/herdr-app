#!/usr/bin/perl
# Fake Pi child that asks the relay for egress itself, as pi-sandbox's in-process proxy
# does. Run with `exec` from the relay's harness wrapper, so this process's pid is the
# relay's child pid. Arguments are ignored.
#
#   FAKE_DIR             working folder. Each child takes the first free slot N
#                        (slot.N, created exclusively), writes its pid to pid.N, asks for
#                        the hosts listed in plan.N (comma-separated; none if absent), and
#                        appends "<host> <reply line>" to replies.N.
#   FAKE_EGRESS_SOCK     the egress socket path
#   FAKE_EGRESS_CLAIM    sessionId every request claims (default "local")
#   FAKE_EGRESS_HANGUP   1: after sending each request, wait (up to 10 s) for the file
#                        hangup.N, then close that connection without reading the reply
#   FAKE_EGRESS_VIA_CHILD 1: each request is sent by a forked grandchild, not this process
#   FAKE_EGRESS_WAIT     1: wait (up to 10 s) for the file ask.N before asking anything
#   FAKE_AFTER           serve: read every reply, then read stdin until EOF (default)
#                        exit:  wait (up to 10 s) for the file go.N; fork a holder that
#                               keeps the open connections (stdio closed, gone after 5 s);
#                               then exit at once, so asks stay pending past this exit
#                        close-stdout: close stdout, then stay alive for 30 s
use strict;
use warnings;
use Fcntl qw(O_CREAT O_EXCL O_WRONLY);
use IO::Handle;
use IO::Socket::UNIX;
use Socket qw(SOCK_STREAM);

my $dir  = $ENV{FAKE_DIR}         or die "FAKE_DIR is required\n";
my $path = $ENV{FAKE_EGRESS_SOCK} or die "FAKE_EGRESS_SOCK is required\n";
my $claim = $ENV{FAKE_EGRESS_CLAIM} // 'local';
my $after = $ENV{FAKE_AFTER}        // 'serve';

my $slot = 1;
until (sysopen(my $fh, "$dir/slot.$slot", O_CREAT | O_EXCL | O_WRONLY)) {
    $slot++;
    die "no free slot\n" if $slot > 50;
}
write_file("$dir/pid.$slot", "$$\n");

my @hosts;
if (open(my $plan, '<', "$dir/plan.$slot")) {
    my $line = <$plan> // '';
    chomp $line;
    @hosts = grep { length } split /,/, $line;
}

sub write_file {
    my ($file, $text) = @_;
    open(my $out, '>>', $file) or die "open $file: $!\n";
    print $out $text;
    close $out;
}

sub request {
    my ($i, $host) = @_;
    return sprintf(
        '{"reqId":"r%d-%d","sessionId":"%s","spaceId":"default","hostname":"%s","port":443,"process":"fake","threadChild":false}' . "\n",
        $slot, $i, $claim, $host);
}

sub wait_for {
    my ($file) = @_;
    my $waited = 0;
    until (-e $file) {
        select(undef, undef, undef, 0.02);
        last if ++$waited > 500;
    }
}

sub connect_egress {
    my $c = IO::Socket::UNIX->new(Type => SOCK_STREAM, Peer => $path)
      or die "connect $path: $!\n";
    $c->autoflush(1);
    return $c;
}

wait_for("$dir/ask.$slot") if (($ENV{FAKE_EGRESS_WAIT} // '') eq '1');

my @open;
for my $i (0 .. $#hosts) {
    my $host = $hosts[$i];
    if (($ENV{FAKE_EGRESS_VIA_CHILD} // '') eq '1') {
        my $pid = fork() // die "fork: $!\n";
        if ($pid == 0) {
            close STDIN;
            close STDOUT;
            my $c = connect_egress();
            print $c request($i, $host);
            my $reply = <$c> // "EOF\n";
            write_file("$dir/replies.$slot", "$host $reply");
            exit 0;
        }
        next;
    }
    my $c = connect_egress();
    print $c request($i, $host);
    if (($ENV{FAKE_EGRESS_HANGUP} // '') eq '1') {
        wait_for("$dir/hangup.$slot");
        close $c;
        next;
    }
    push @open, [$host, $c];
}

if ($after eq 'close-stdout') {
    # Stay alive with stdout closed: the relay sees EOF but this process runs on.
    close STDOUT;
    sleep 30;
    exit 0;
}

if ($after eq 'exit') {
    # Wait for the test to see the ask queued while this child was alive.
    wait_for("$dir/go.$slot");
    if (@open) {
        my $pid = fork() // die "fork: $!\n";
        if ($pid == 0) {
            close STDIN;
            close STDOUT;
            close STDERR;
            sleep 5;
            exit 0;
        }
    }
    exit 0;
}

for my $pair (@open) {
    my ($host, $c) = @$pair;
    my $reply = <$c> // "EOF\n";
    write_file("$dir/replies.$slot", "$host $reply");
}
while (my $line = <STDIN>) { }
exit 0;
