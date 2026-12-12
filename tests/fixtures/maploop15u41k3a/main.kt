import java.util.LinkedList
import java.util.TreeMap
import java.util.TreeSet

class P {
    fun a(m: LinkedHashMap<String, Long>) { for (v in m.values) println(v) }
    fun b(m: Map<String, Long>) { for (v in m.values) println(v) }
    fun c(m: HashMap<String, Long>) { for (k in m.keys) println(k) }
    fun d(m: HashMap<String, Long>) { for (e in m.entries) println(e) }
    fun e(l: ArrayList<String>) { for (s in l) println(s) }
    fun f(l: MutableList<String>) { for (s in l) println(s) }
    fun g(m: TreeMap<String, Long>) { for (v in m.values) println(v) }
    fun h(m: MutableMap<String, Long>) { for (v in m.values) println(v) }
    fun i(m: LinkedHashMap<String, Long>) { for (k in m.keys) println(k) }
    fun j(m: LinkedHashMap<String, Long>) { for (e in m.entries) println(e) }
    fun k(m: MutableMap<String, Long>) { for (e in m.entries) println(e) }
    fun l(m: MutableMap<String, Long>) { for (k in m.keys) println(k) }
    fun n(s: HashSet<String>) { for (x in s) println(x) }
    fun o(s: TreeSet<String>) { for (x in s) println(x) }
    fun q(l: LinkedList<String>) { for (x in l) println(x) }
}

class Item(val category: String, val cents: Long)

class Entry(val item: Item) {
    fun total(): Long = item.cents
}

class Inventory {
    private val entries = LinkedHashMap<String, Entry>()

    fun totals(): Map<String, Long> {
        val out = sortedMapOf<String, Long>()
        for (e in entries.values) {
            out[e.item.category] = (out[e.item.category] ?: 0L) + e.total()
        }
        return out
    }
}

fun main() {
    P().a(LinkedHashMap())
    println(Inventory().totals())
}
