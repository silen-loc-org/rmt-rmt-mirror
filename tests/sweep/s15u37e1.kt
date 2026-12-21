// Local functions nested in a local function that takes the member's `this` (row 15u37e1): the inner one
// takes `this` (and a captured local of the member) through the outer one, which passes them on.
class C(val k: Int) {
    fun run(x: Int): Int {
        fun outer(z: Int): Int {
            fun inner(y: Int): Int = y + k
            fun other(q: Int): Int = inner(q) + 7
            return other(z) + inner(z)
        }
        return outer(x)
    }
}

class D(val k: Int) {
    fun run(x: Int): Int {
        var acc = 0
        fun outer(z: Int): Int {
            fun mid(y: Int): Int {
                fun inner(w: Int): Int {
                    acc += w
                    return w + k + x
                }
                return inner(y) + 1
            }
            return mid(z) * 3 + k
        }
        return outer(x) + outer(x + 1) + acc
    }
}

class G<T : Any>(val v: T) {
    fun run(x: T): List<T> {
        val out = mutableListOf<T>()
        fun outer(z: T) {
            fun inner(y: T): T {
                out.add(y)
                return y
            }
            inner(z)
            out.add(v)
        }
        outer(x)
        return out
    }
}

fun main() {
    println(C(4).run(5))
    println(D(4).run(5))
    println(G("a").run("b"))
}
