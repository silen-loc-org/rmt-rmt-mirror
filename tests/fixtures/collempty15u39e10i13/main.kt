import java.util.HashMap

fun valuesAny(m: HashMap<Int, String>): Boolean = m.values.any { it.length > 1 }
fun valuesAll(m: HashMap<Int, String>): Boolean = m.values.all { it.length > 0 }
fun valuesCount(m: HashMap<Int, String>): Int = m.values.count { it.length > 1 }
fun mutableAny(xs: MutableCollection<Int>): Boolean = xs.any { it > 1 }
fun mutableAll(xs: MutableCollection<Int>): Boolean = xs.all { it > 0 }
fun mutableCount(xs: MutableCollection<Int>): Int = xs.count { it > 1 }
fun collectionAny(xs: Collection<String>): Boolean = xs.any { it.length > 2 }
fun listAny(xs: List<String>): Boolean = xs.any { it.length > 2 }
fun setAny(xs: Set<String>): Boolean = xs.any { it.length > 2 }
fun iterableAny(xs: Iterable<String>): Boolean = xs.any { it.length > 2 }
fun arrayListAny(xs: ArrayList<String>): Boolean = xs.any { it.length > 2 }

fun main() {
    val m = HashMap<Int, String>()
    m[1] = "a"
    m[2] = "bb"
    println(valuesAny(m))
    println(valuesAll(m))
    println(valuesCount(m))
    val xs = mutableListOf(1, 2, 3)
    println(mutableAny(xs))
    println(mutableAll(xs))
    println(mutableCount(xs))
    println(collectionAny(listOf("abc")))
    println(listAny(listOf("ab")))
    println(setAny(setOf("abc")))
    println(iterableAny(listOf("abc")))
    println(arrayListAny(arrayListOf("ab")))
    println(mutableAny(m.values.map { it.length }.toMutableList()))
    println(valuesAny(HashMap<Int, String>()))
}
