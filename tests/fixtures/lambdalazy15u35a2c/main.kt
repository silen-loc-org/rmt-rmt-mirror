fun main() {
    run {
        val n by lazy { 1 }
        println(n)
    }
    run {
        val m by lazy { "text" }
        println(m + "!")
    }
}
