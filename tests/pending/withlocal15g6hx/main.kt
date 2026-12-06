package p

class A(val n: Int) {
    fun t() {
        val a = A(1)
        with(a) { println(n) }
    }
}
