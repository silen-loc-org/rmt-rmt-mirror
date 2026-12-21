object Counter {
    var k = 0

    fun bump() {
        apply { k++ }
    }

    fun pre() {
        apply { ++k }
    }

    fun plus() {
        apply { k += 2 }
    }

    fun set() {
        apply { k = 3 }
    }

    fun value(): Int {
        val r = run { k++ }
        return r
    }

    fun ret(): Int = run { ++k }

    fun withStmt() {
        with(this) { k++ }
    }

    fun assignWith() {
        with(this) { k = 6 }
    }
}

class Holder {
    companion object {
        var n = 0

        fun stmt() {
            run { n++ }
        }

        fun pre(): Int = run { ++n }

        fun applyInc() {
            apply { n++ }
        }

        fun plus() {
            apply { n += 2 }
        }

        fun assign() {
            run { n = 7 }
        }
    }
}

fun main() {
    Counter.bump()
    Counter.pre()
    Counter.plus()
    println(Counter.value())
    println(Counter.ret())
    Counter.withStmt()
    Counter.assignWith()
    println(Counter.k)
    Counter.set()
    println(Counter.k)
    Holder.stmt()
    println(Holder.pre())
    Holder.applyInc()
    Holder.plus()
    Holder.assign()
    println(Holder.n)
}
