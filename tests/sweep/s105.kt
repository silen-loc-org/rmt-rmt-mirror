// Built-in members whose JVM name differs from their Kotlin name, on Kotlin- and Java-typed receivers.
enum class Color { RED, GREEN }

fun wide(n: Number): Long = n.toLong()
fun narrow(n: Number): Int = n.toInt()

fun main() {
    val ml: MutableList<Int> = mutableListOf(1, 2, 3)
    println(ml.removeAt(0))
    val al = ArrayList<Int>()
    al.add(5)
    al.add(6)
    println(al.removeAt(1))
    println(al.size)
    val ll = java.util.LinkedList<String>()
    ll.add("a")
    ll.add("b")
    println(ll.removeAt(0))
    println(ll.size)
    val sb = StringBuilder("hello")
    println(sb.length)
    println(sb[1])
    val cs: CharSequence = "xyz"
    println(cs.length)
    println(cs[2])
    val ms: MutableMap<String, Int> = hashMapOf("a" to 1)
    println(ms.size)
    println(ms.keys)
    println(ms.values)
    println(ms.entries)
    val hm = HashMap<String, Int>()
    hm["k"] = 2
    println(hm.size)
    println(hm.keys)
    println(Color.GREEN.name)
    println(Color.GREEN.ordinal)
    println(Thread.State.NEW.name)
    println(Thread.State.NEW.ordinal)
    println(RuntimeException("boom").message)
    println(narrow(3.7))
    println(wide(3.7))
}
