open class Base

fun <R : Base> pick(value: Any, target: R): R = value as R

fun <R : Base> cast(value: Base): R = value as R

fun main() {
    val b = Base()
    println(pick(b, b) === b)
    println(cast<Base>(b) === b)
}
