// Two inline lambdas in one inline call: `g(f(x))`, whose arguments are inline lambdas themselves.
inline fun <T, R> chain(x: T, f: (T) -> R, g: (R) -> R): R = g(f(x))

inline fun <T> twiceApply(x: T, f: (T) -> T, g: (T) -> T): T = g(f(g(x)))

fun main() {
    println(chain("go", { it.uppercase() }, { it + "!" }))
    println(chain(3, { it * 10 }, { it + 1 }))
    println(chain(2.5, { it.toInt() }, { it * it }))
    println(twiceApply(1, { it + 2 }, { it * 3 }))
    println(twiceApply("a", { it + "b" }, { it + "c" }))
    val nested = chain(4, { chain(it, { v -> v + 1 }, { v -> v * 2 }) }, { it - 1 })
    println(nested)
}
