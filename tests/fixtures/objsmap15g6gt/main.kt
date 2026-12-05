object Registry {
    val names = listOf("a", "bb").map { it.length }
}

enum class Kind(val f: (Int) -> Int) {
    A({ listOf(it).map { x -> x + 1 }.first() }),
    B({ it });
}

interface Shape {
    companion object {
        val sizes = listOf(1, 2).map { it * 3 }
    }
}

fun main() {
    println(Registry.names)
    println(Kind.A.f(1))
    println(Shape.sizes)
    println(twice(2))
}
