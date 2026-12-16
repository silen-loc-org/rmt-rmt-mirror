class Tri(val a: Double) { fun area(): Double = a }
class Box(val n: Long) { fun get(): Long = n }
class Wrap(val s: String?) { fun len(): Int = s!!.length }
fun tri(n: Int): Tri? = if (n > 0) Tri(n * 1.5) else null
fun box(n: Int): Box? = if (n > 0) Box(n * 10L) else null
fun main() {
    for (i in listOf(0, 1, 2)) {
        println(tri(i)?.area()?.toInt())
        println(box(i)?.get()?.toInt())
        println(tri(i)?.area()?.toLong())
    }
    println(tri(3)?.area()?.toInt() ?: -1)
    println(tri(0)?.area()?.toInt() ?: -1)
    val w: Wrap? = Wrap("abc")
    println(w?.len()?.toLong())
}
