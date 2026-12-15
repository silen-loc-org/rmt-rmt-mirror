import java.util.LinkedList

fun fLF(l: LinkedList<Int>): Int = l.getFirst()
fun fLL(l: LinkedList<Int>): Int = l.getLast()
fun fLRM(l: LinkedList<Int>): Int = l.removeFirst()
fun fML(m: MutableList<Int>): Int = m.removeFirst()

fun main() {
    val l = LinkedList<Int>()
    l.add(1)
    l.add(2)
    println(fLF(l))
    println(fLL(l))
    println(fLRM(l))
    println(fML(mutableListOf(3, 4)))
}
