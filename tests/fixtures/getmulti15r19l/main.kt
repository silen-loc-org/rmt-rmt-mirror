var top = 2
    get() {
        val a = 1
        return field + a
    }

class Box {
    val y = 4
        get() {
            val a = 1
            return field + a
        }

    val z = 5
        get() {
            if (field > 3) {
                return 1
            }
            return field
        }

    val w = 6
        get() {
            val k = field * 2
            when (k) {
                12 -> return 1
                else -> return k
            }
        }

    private var p = 7
        get() {
            val b = 2
            return field * b
        }

    fun show() = y + z + w + p
}

object Counter {
    var n = 1
        get() {
            val m = 3
            return field * m
        }

    fun show() = n + 1
}

fun main() {
    println(top)
    println(Box().y)
    println(Box().z)
    println(Box().w)
    println(Box().show())
    println(Counter.n)
    println(Counter.show())
}
