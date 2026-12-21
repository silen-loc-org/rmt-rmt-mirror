// Lambdas in the members and computed getters of a value class: each captures the underlying value as `this`.
@JvmInline
value class Half(val raw: Int) {
    fun scaled(x: Int): Int {
        val f = { y: Int -> y * raw }
        return f(x)
    }

    fun plusOne(): Int {
        val g = { raw + 1 }
        return g()
    }

    fun doubled(): Int = run { raw * 2 }

    val lazyish: Int
        get() {
            val h = { raw * 3 }
            return h()
        }

    fun nested(): Int {
        val f = { val h = { raw * 2 }; h() + 1 }
        return f()
    }
}

@JvmInline
value class Cents(val raw: Long) {
    fun add(o: Cents): Cents {
        val g = { raw + o.raw }
        return Cents(g())
    }

    val twice: Long
        get() {
            val h = { raw * 2 }
            return h()
        }

    fun isNegative(): Boolean {
        val g = { raw < 0 }
        return g()
    }
}

fun main() {
    println(Half(3).scaled(4))
    println(Half(5).plusOne())
    println(Half(5).doubled())
    println(Half(5).lazyish)
    println(Half(4).nested())
    println(Cents(5).add(Cents(3)))
    println(Cents(4).twice)
    println(Cents(-5).isNegative())
}
