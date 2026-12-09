abstract class Holder : List<MutableList<out Any>>

fun main() {
    val h: Holder? = null
    println(h == null)
}
