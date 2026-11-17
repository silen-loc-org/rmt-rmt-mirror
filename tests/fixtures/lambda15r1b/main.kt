class Plain(val seed: Int) {
    val f: () -> String = { "p" + seed }
}

class Lambdas {
    val g: (Int) -> Int = { it + 1 }
}

val top: () -> String = { "t" }

fun main(args: Array<String>) {
    println(Plain(4).f())
    println(Lambdas().g(1))
    println(top())
}
