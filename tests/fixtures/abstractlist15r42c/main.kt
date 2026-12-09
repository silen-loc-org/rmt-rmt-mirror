abstract class SetHolder : List<MutableSet<String>>

abstract class MapHolder : List<MutableMap<String, Int>>

abstract class CollHolder : List<MutableCollection<Int>>

fun main() {
    val a: SetHolder? = null
    val b: MapHolder? = null
    val c: CollHolder? = null
    println(a == null)
    println(b == null)
    println(c == null)
}
