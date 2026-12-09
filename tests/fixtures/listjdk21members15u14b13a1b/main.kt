fun main() {
    val list = listOf(1, 2, 3)
    println(list.reversed())
    println(list.first())
    val m = mutableListOf(1, 2, 3)
    println(m.reversed())
    println(m.removeFirst())
    println(m.removeLast())
    m.addFirst(9)
    m.addLast(8)
    println(m)
}
