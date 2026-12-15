import java.util.LinkedList
import java.util.ArrayList
import java.util.ArrayDeque
import java.util.LinkedHashSet

fun fLP(l: LinkedList<Int>): Int = l.first
fun fAP(l: ArrayList<Int>): Int = l.first
fun fDP(l: ArrayDeque<Int>): Int = l.first
fun fSP(l: LinkedHashSet<Int>): Int = l.first
fun fLL(l: LinkedList<Int>): Int = l.last

fun main() {
    println(fLP(LinkedList<Int>().apply { add(3); add(4) }))
    println(fLL(LinkedList<Int>().apply { add(3); add(4) }))
    println(fAP(ArrayList<Int>().apply { add(5) }))
    println(fDP(ArrayDeque<Int>().apply { add(6) }))
    println(fSP(LinkedHashSet<Int>().apply { add(7) }))
}
