fun run2(f: Array<String>.() -> Int) = arrayOf("a", "bb").f()

fun run3(f: Array<Int>.(Int) -> Int) = arrayOf(1, 2, 3).f(10)

fun main() {
    println(run2 { this.size })
    println(run2 { this.joinToString("+") { it.uppercase() }.length + this.size })
    println(run3 { this.sum() + it })
    val lens = run2 { this.map { it.length }.sum() }
    println(lens)
}
