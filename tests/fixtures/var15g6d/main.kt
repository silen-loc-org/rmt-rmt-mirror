fun bump(by: Int) {
    base = base + by
    name = "b$base"
}

fun main() {
    bump(2)
    label = name
    base = 7
    println(base)
    println(name)
    println(twist())
    println(label)
}
