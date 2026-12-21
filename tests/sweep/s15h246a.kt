abstract class C {
    abstract val step: Int
    fun tick(): Int = step * 2
}

class D : C() {
    override val step: Int = 3
}

open class Open(val n: Int) {
    open val size: Int = 4
    fun twice(): Int = size * 2 + n
}

class OpenSub : Open(9) {
    override val size: Int = 6
}

class Final {
    val fin: Int = 7
    fun read(): Int = fin + this.fin
}

class Priv {
    private val secret: Int = 11
    fun read(): Int = secret
}

interface Named {
    val name: String get() = "named"
    fun show(): String = name + "!"
}

class NamedImpl : Named

abstract class Counter {
    abstract var step: Int
    abstract var label: String
    var total: Int = 0
    fun next(): Int {
        step++
        return step
    }
    fun rename(): String {
        label = "x"
        return label
    }
    fun reset(): Int {
        step = 5
        return step
    }
    fun bump(): Int {
        step += 2
        total += step
        return total
    }
}

class CounterImpl : Counter() {
    override var step: Int = 1
    override var label: String = "c"
}

interface Shape {
    val sides: Int
}

abstract class Poly(override val sides: Int) : Shape {
    protected abstract val edge: Double
    fun area(): Double = sides * edge * edge
}

open class Sq(override val edge: Double) : Poly(4) {
    fun twiceEdge(): Double = edge * 2
}

class Big : Sq(3.0) {
    fun e(): Double = edge
}

abstract class A {
    abstract val x: Int
    abstract var y: Int
}

abstract class B : A() {
    fun both(): Int {
        y = x + 1
        return y
    }
}

class E : B() {
    override val x: Int = 4
    override var y: Int = 0
    fun own(): Int = x + y
}

fun poke(a: A): Int {
    a.y = 9
    a.y += 1
    return a.x + a.y
}

fun main() {
    val ea: A = E()
    println(poke(ea))
    println(E().both())
    println(E().own())
    val eb: B = E()
    println(eb.x)
    println(eb.y)
    println(D().tick())
    println(OpenSub().twice())
    println(Final().read())
    println(Priv().read())
    println(NamedImpl().show())
    val c = CounterImpl()
    println(c.reset())
    println(c.bump())
    println(Big().e())
    println(Big().area())
    println(D().step)
    println(Sq(2.0).twiceEdge())
    println(c.next())
    println(c.rename())
}
