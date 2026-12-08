fun same(a: List<Int>, b: List<Int>) =
    a.all { x -> b.any { it == x } } &&
        b.all { y -> a.any { it == y } }

fun three(a: List<Int>, b: List<Int>) = if (a.all { x -> b.any { it == x } }) 1 else 2

fun main() {
    println(same(listOf(1), listOf(1)))
    println(three(listOf(1), listOf(2)))
}
