import java.util.LinkedList
import java.util.ArrayList

fun firstOf(l: LinkedList<Int>): Int = l.getFirst()
fun lastOf(l: LinkedList<Int>): Int = l.getLast()
fun takeFirst(l: LinkedList<Int>): Int = l.removeFirst()
fun firstArr(a: ArrayList<Int>): Int = a.getFirst()

fun main() {
    val l = LinkedList<Int>()
    l.add(10)
    l.add(20)
    l.add(30)
    println(firstOf(l))
    println(lastOf(l))
    println(takeFirst(l))
    println(l.size)
    val a = ArrayList<Int>()
    a.add(7)
    println(firstArr(a))
}
