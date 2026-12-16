class Box(val k: Int) {
    private fun f(i: Int): Int = i + k
    fun pub(i: Int): Int = i * k

    fun viaThis(): Array<Int> = Array(3, this::f)

    fun viaPub(): Array<Int> = Array(3, this::pub)

    fun viaLocal(): Array<Int> {
        val r = Box(4)
        return Array(3, r::f)
    }
}

fun viaNull(r: Box?): Array<Int> = Array(3, r!!::pub)

fun viaSmart(r: Box?) {
    if (r != null) {
        val b = Array(3, r::pub)
        println(b.joinToString())
    }
}

fun main() {
    val bx = Box(2)
    println(bx.viaThis().joinToString())
    println(bx.viaPub().joinToString())
    println(bx.viaLocal().joinToString())
    println(viaNull(Box(3)).joinToString())
    viaSmart(Box(5))
}
