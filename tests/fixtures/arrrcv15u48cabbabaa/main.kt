fun run2(f: Array<String>.() -> Int) = arrayOf("a").f()

fun main() {
    println(run2 { this.size })
}
