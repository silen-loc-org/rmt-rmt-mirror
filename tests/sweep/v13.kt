import java.util.ArrayDeque
fun main() { val q = ArrayDeque<Int>(); q.addLast(1); q.addLast(2); q.addFirst(0); println(q.pollFirst()); println(q.size); println(q.peekLast()) }
