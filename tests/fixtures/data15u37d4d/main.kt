class Holder(val seed: Int) {
    fun make(k: Int): String {
        data class Pair2(val a: Int, val b: String?) {
            fun total(): Int = a + 1
        }
        val p = Pair2(seed + k, "x")
        return p.toString() + p.copy(b = null).hashCode()
    }
}

fun main() {
    data class Pt(val x: Int, val y: Int)
    val p = Pt(1, 2)
    println(p)
    println(p.copy(y = 5).y)
    println(p.component1())
    println(p == Pt(1, 2))
    println(Holder(3).make(4))
}
