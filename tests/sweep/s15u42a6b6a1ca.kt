import java.util.ArrayDeque
import java.util.ArrayList
import java.util.LinkedHashSet
import java.util.LinkedList

fun firstLinked(l: LinkedList<Int>): Int = l.first
fun lastLinked(l: LinkedList<Int>): Int = l.last
fun firstList(l: ArrayList<Int>): Int = l.first
fun firstDeque(l: ArrayDeque<Int>): Int = l.first
fun firstSet(l: LinkedHashSet<Int>): Int = l.first

fun main() {
    val linked = LinkedList<Int>().apply { add(3); add(4); add(5) }
    println(firstLinked(linked))
    println(lastLinked(linked))
    println(firstList(ArrayList<Int>().apply { add(6) }))
    println(firstDeque(ArrayDeque<Int>().apply { add(7) }))
    println(firstSet(LinkedHashSet<Int>().apply { add(8) }))
    val total = firstLinked(linked) + lastLinked(linked)
    println("total=$total")
}
