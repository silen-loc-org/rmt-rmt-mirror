// An override with no visibility modifier of an internal property inherits internal (row 15u37n2).
open class Base {
    internal open val kind: String = "base"
}

class Derived : Base() {
    override val kind: String = "derived"
}

class Mid : Base() {
    override val kind: String get() = "mid"
}

fun main() {
    println(Derived().kind)
    println(Mid().kind)
    val b: Base = Derived()
    println(b.kind)
}
