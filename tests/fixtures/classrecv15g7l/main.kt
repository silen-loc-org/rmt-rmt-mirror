class Box(val v: Int) {
    inline fun map(f: (Int) -> Int): Int = f(v)
}

inline fun apply(v: Int, f: (Int) -> Int): Int = f(v)

fun use(b: Box): Int = b.map { it + 1 }

fun main() {
    val b = Box(3)
    println(b.map { it * 2 })
    println(use(b))
    println(apply(4) { it - 1 })
}
