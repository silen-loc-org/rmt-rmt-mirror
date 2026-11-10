fun run0(f: () -> Unit) {
    f()
    f()
}

fun greet(name: String, f: () -> Unit) {
    println(name)
    f()
}

fun main() {
    run0 { println("one") }
    run0 {
        println("two")
        println("three")
    }
    greet("x") { println("four") }
}
