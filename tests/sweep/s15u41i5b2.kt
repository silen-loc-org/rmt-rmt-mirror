inline fun <T> guard(f: () -> T): T {
    val r = f()
    return r
}

inline fun twice(x: Int): Int = x * 2

class Box(val v: Int) {
    fun get(): Int = guard { v + 1 }
    fun dbl(): Int = twice(v)
    fun later(): () -> Int = { twice(v) + 1 }
}

object Util {
    inline fun pick(x: Int): Int {
        val y = x + 1
        return y
    }
}

fun useUtil(x: Int): Int = Util.pick(x) + 1

fun main() {
    println(Box(3).get())
    println(Box(3).dbl())
    println(Box(3).later()())
    println(useUtil(4))
}
