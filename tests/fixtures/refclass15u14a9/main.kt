fun apply2(f: (Int) -> Int, x: Int) = f(f(x))

interface Named { val name: String }

class D(n: Named) : Named by n

fun objects(): D {
    val d = D(object : Named { override val name = "del" })
    return d
}

fun main() {
    println(apply2({ it + 3 }, 1))
    println(apply2(Int::inc, 1))
    println(apply2(Int::dec, 1))
    println(objects().name)
}
