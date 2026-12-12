interface W8 {
    fun speed(): Int = 5
}

interface S8 {
    fun speed(): Int = 7
}

class Duck : W8, S8 {
    override fun speed(): Int = maxOf(super<W8>.speed(), super<S8>.speed())
}

class Mix : W8 {
    fun a(): Int = maxOf(super<W8>.speed(), 3)
    fun b(): Int = maxOf(3, super<W8>.speed())
    fun c(): Int = maxOf(this.speed(), 3)
    fun d(): Int = 1 + super<W8>.speed()
}

open class Base {
    open fun speed(): Int = 4
}

class Sub : Base() {
    override fun speed(): Int = maxOf(super.speed(), 3)
}

class Sub2 : Base() {
    override fun speed(): Int = minOf(super.speed(), 9)
}

class Sub3 : Base() {
    override fun speed(): Int = super.speed().coerceAtLeast(6)
}

fun main() {
    println(Duck().speed())
    println(Mix().a())
    println(Mix().b())
    println(Mix().c())
    println(Mix().d())
    println(Sub().speed())
    println(Sub2().speed())
    println(Sub3().speed())
}
