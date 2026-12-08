open class Box(val name: String)

class Labeled(name: String, val label: String) : Box(name)

fun Box.withLabel(label: String?) = when (label) {
    null -> this

    else -> Labeled(name, label)
}

fun describe(text: String?): String = when (text) {
    null -> "none"
    "a", "c" -> "a or c"
    else -> text
}

fun main() {
    println(Box("x").withLabel(null).name)
    println(Box("y").withLabel("l").name)
    println(describe(null))
    println(describe("a"))
    println(describe("b"))
}
