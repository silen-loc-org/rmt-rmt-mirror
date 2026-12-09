// `xs.mapIndexed { i, x -> i + x }`: the inlined loop of the library `mapIndexed`. Measured: byte-identical (row 15u23b).
fun main() {
    val xs = listOf(10, 20)
    println(xs.mapIndexed { i, x -> i + x })
}
