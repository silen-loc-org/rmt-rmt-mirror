// `any`, `all`, `count` over a `Collection` static type (`HashMap.values`, a `MutableCollection` parameter): the body's
// `this is Collection` is true there, so kotlinc drops the test. A `List`, `Set`, `Iterable` and `ArrayList` receiver keeps it.
import java.util.HashMap

fun valueAny(m: HashMap<Int, String>): Boolean = m.values.any { it.length > 1 }
fun valueAll(m: HashMap<Int, String>): Boolean = m.values.all { it.isNotEmpty() }
fun valueCount(m: HashMap<Int, String>): Int = m.values.count { it.length > 1 }
fun mutableAny(xs: MutableCollection<Int>): Boolean = xs.any { it > 1 }
fun emptyMutable(xs: MutableCollection<Int>): Boolean = xs.all { it > 0 }
fun listAny(xs: List<String>): Boolean = xs.any { it.length > 2 }
fun setAny(xs: Set<String>): Boolean = xs.any { it.length > 2 }
fun iterableAny(xs: Iterable<String>): Boolean = xs.any { it.length > 2 }
fun arrayListCount(xs: ArrayList<String>): Int = xs.count { it.length > 2 }

fun main() {
    val m = HashMap<Int, String>()
    m[1] = "a"
    m[2] = "bb"
    println(valueAny(m))
    println(valueAll(m))
    println(valueCount(m))
    println(valueAny(HashMap<Int, String>()))
    val xs = mutableListOf(1, 2, 3)
    println(mutableAny(xs))
    println(emptyMutable(mutableListOf()))
    println(listAny(listOf("ab")))
    println(setAny(setOf("abc")))
    println(iterableAny(listOf("abc")))
    println(arrayListCount(arrayListOf("abc", "d")))
}
