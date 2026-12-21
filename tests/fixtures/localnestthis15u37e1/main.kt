class C(val k: Int) {
    fun run(x: Int): Int {
        fun outer(z: Int): Int {
            fun inner(y: Int): Int = y + k
            return inner(z) * 2
        }
        return outer(x)
    }
}

class D(val k: Int) {
    fun run(x: Int): Int {
        fun outer(z: Int): Int {
            fun mid(y: Int): Int {
                fun inner(w: Int): Int = w + k + x
                return inner(y) + 1
            }
            return mid(z) * 3 + k
        }
        return outer(x) + outer(x + 1)
    }
}

fun main() {
    println(C(4).run(5))
    println(D(4).run(5))
}
