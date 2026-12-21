fun w(): Int {
    val f = {
        open class A(val n: Int) {
            open fun g(): Int = n
        }
        class B(val m: Int) : A(m + 1) {
            override fun g(): Int = m * 3
        }
        B(2).g() + A(1).g()
    }
    return f()
}

fun main() {
    println(w())
}
