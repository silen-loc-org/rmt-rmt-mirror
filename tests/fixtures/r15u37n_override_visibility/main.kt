// An override of a protected property keeps the protected getter: an overriding property inherits the visibility of the overridden one.
open class Base(label: String) {
    protected open val kind: String = "base"

    open fun describe(): String = "base:$kind"
}

class Derived : Base("x") {
    override val kind: String = "derived"

    override fun describe(): String = "derived:$kind"
}

fun main() {
    println(Derived().describe())
}
