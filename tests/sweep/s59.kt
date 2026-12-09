class Node(val v: Int, val next: Node?)
fun sum(n: Node?): Int = if (n == null) 0 else n.v + sum(n.next)
fun main() { println(sum(Node(1, Node(2, Node(3, null))))) }
