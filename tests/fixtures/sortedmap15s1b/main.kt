import java.util.AbstractMap
import java.util.ArrayList
import java.util.HashMap
import java.util.LinkedList
import java.util.NavigableMap
import java.util.SortedMap
import java.util.TreeMap

fun String.sty(): String = this + "!"

fun mk(): String = "x"

fun flatSorted(m: SortedMap<String, String>) = m.flatMap { (k, v) -> listOf(k.sty(), v.sty()) }

fun flatTree(m: TreeMap<String, String>) = m.flatMap { (k, v) -> listOf(k.sty()) }

fun flatHash(m: HashMap<String, String>) = m.flatMap { (k, v) -> listOf(k.sty()) }

fun valueSorted(m: SortedMap<String, String>) = m.getValue("a").sty()

fun valueTree(m: TreeMap<String, String>) = m.getValue("a").sty()

fun valueNavigable(m: NavigableMap<String, String>) = m.getValue("a").sty()

fun valueAbstract(m: AbstractMap<String, String>) = m.getValue("a").sty()

fun keysSorted(m: SortedMap<String, String>) = m.map { it.key.sty() }

fun firstArray(l: ArrayList<String>) = l.first().sty()

fun firstLinked(l: LinkedList<String>) = l.first().sty()

fun putCall(m: SortedMap<String, String>, k: String): String = m.getOrPut(k) { mk() }

fun putConstant(m: SortedMap<String, String>, k: String): String = m.getOrPut(k) { "b" }

fun putNew(m: SortedMap<String, String>, k: String): String {
    return m.getOrPut(k) { String() }
}

fun putLength(m: SortedMap<String, String>, k: String): Int = m.getOrPut(k) { "b" }.length

fun putCallLength(m: SortedMap<String, String>, k: String): Int = m.getOrPut(k) { mk() }.length

fun putTree(m: TreeMap<String, String>, k: String): String = m.getOrPut(k) { "b" }

fun putTreeLength(m: TreeMap<String, String>, k: String): Int = m.getOrPut(k) { "b" }.length

fun main() {
    val m = sortedMapOf("a" to "b")
    println(flatSorted(m))
    println(valueSorted(m))
    println(putCall(m, "c") + putConstant(m, "d") + putNew(m, "e"))
}
