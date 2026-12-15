open class Greeting(protected open val who: String) {
    fun say(): String = "hi " + who
}

class LoudGreeting(override val who: String) : Greeting(who.uppercase()) {
    fun both(): String = "${say()} / ${who}"
}

open class Base {
    protected open val label: String = "base"
    internal open val code: Int = 1
    protected open fun tag(): String = "tag"
}

open class Mid : Base() {
    override val label: String = "mid"
    override val code: Int = 2
    override fun tag(): String = "mid-" + super.tag()
    fun show(): String = tag()
}

class Leaf : Mid() {
    override val label: String = "leaf"
    fun name(): String = label
}

abstract class A {
    protected open var v: Int = 1
    internal open val i: String = "i"
    protected open fun f(): String = "f"
    internal open fun g(): String = "g"
    protected abstract val ab: String
    protected open val pv: String = "pv"
}

abstract class Abs {
    protected abstract val name: String
    internal abstract fun run(): String
}

class B(override var v: Int) : A() {
    override val i: String = "bi"
    override fun f(): String = "bf"
    override fun g(): String = "bg"
    override val ab: String = "bab"
    override val pv: String = "bpv"
}

class C : Abs() {
    override val name: String = "c"
    override fun run(): String = name
}

class D(override val i: String) : A() {
    override val ab: String get() = "d"
}

open class M : A() {
    override val ab: String = "m"
    override val pv: String = "m"
}

class N : M() {
    override val pv: String = "n"
}

class Q(override val ab: String) : M() {
    fun ab2(): String = ab
}

class B1 : Base2() {
    override fun g(): String = "b1g"
}

open class Base2 {
    internal open fun g(): String = "g"
}

class B2 : Base2() {
    internal override fun g(): String = "b2g"
}

fun main() {
    println(LoudGreeting("ann").say())
    println(LoudGreeting("ben").both())
    println(Mid().show())
    println(Leaf().name() + Mid().code)
    println(C().run())
    println(B1().g() + B2().g())
}
