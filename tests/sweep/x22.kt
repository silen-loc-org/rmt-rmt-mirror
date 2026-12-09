fun main() { val q = ArrayDeque<Int>(); q.addLast(1); q.addLast(2); q.addFirst(0); println(q.removeFirst()); println(q.last()); println(q.toList()) }
