// An override with no visibility modifier of an internal property inherits internal.
open class Base {
    internal open val kind: String = "base"
}

class Derived : Base() {
    override val kind: String = "derived"
}

fun main() {
    println(Derived().kind)
}
