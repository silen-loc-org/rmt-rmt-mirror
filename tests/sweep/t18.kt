data class Pt(val x: Int, val y: Int)
fun main() { val a = Pt(1, 2); val b = Pt(1, 2); println(a == b); println(a.hashCode() == b.hashCode()); println(setOf(a, b).size); println(a.toString()) }
