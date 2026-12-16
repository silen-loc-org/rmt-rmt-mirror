class Box {
    var label: String = ""
        set(v) = run { println("set " + v) }
    var other: String = ""
        set(v) {
            run { println("other " + v) }
        }
}

fun main() {
    val b = Box()
    b.label = "one"
    b.other = "two"
    println(b.label + "|" + b.other)
}
