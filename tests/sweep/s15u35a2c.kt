fun main() {
    run {
        val n by lazy { 1 }
        println(n)
    }
    run {
        val a = { 2 }
        println(a())
        val m by lazy { listOf(1, 2, 3).sum() }
        println(m + 1)
        println(m)
    }
    run {
        val s by lazy { "x" + 3 }
        val t by lazy { s.length }
        println(t)
    }
    run {
        println(listOf(4, 5).size)
        val q by lazy { 7 }
        println(q)
    }
    println("end")
}
