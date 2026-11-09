fun single(name: String) {
    println("$name")
}

fun suffix(name: String) {
    println("$name!")
}

fun prefix(name: String) {
    println("a$name")
}

fun twice(name: String) {
    println("$name$name")
}

fun wrapped(name: String) {
    println("Hello, $name!")
}

fun plain() {
    println("x")
}

fun relay(name: String) {
    wrapped("[$name]")
}

fun main() {
    single("A")
    suffix("B")
    prefix("C")
    twice("D")
    wrapped("Ada")
    plain()
    relay("E")
}
