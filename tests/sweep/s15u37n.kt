// An override with no visibility modifier of a protected property stays protected; an explicit `public` or an interface's public property does not inherit it.
interface Tagged {
    val tag: String
}

open class Base {
    protected open val kind: String = "base"
    protected open val size: Int get() = 1

    fun show(): String = "$kind/$size"
}

open class Mid : Base() {
    override val kind: String = "mid"
}

class Leaf : Mid() {
    public override val kind: String = "leaf"
    override val size: Int get() = 9
}

class Tagged2 : Base(), Tagged {
    override val tag: String = "t"
    override val kind: String = "tagged"
}

fun main() {
    println(Mid().show())
    println(Leaf().show())
    println(Tagged2().show() + " " + Tagged2().tag)
}
