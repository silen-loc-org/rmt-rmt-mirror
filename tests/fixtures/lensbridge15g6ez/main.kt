package p

interface I1
interface I2
open class Base

class A : I1, Base(), I2
class B : Base(), I1, I2

interface Ext<in IN : Any, OUT> {
    fun get(target: IN): OUT
    fun <R : IN> set(target: R, value: OUT): R = target
}

interface Inj<OUT, in IN : Any> : Ext<IN, OUT>

open class Lens<in IN : Any, OUT>(private val g: (IN) -> OUT) : Ext<IN, OUT> {
    override fun get(target: IN): OUT = g(target)
}

class Impl<in IN : Any, OUT>(g: (IN) -> OUT, private val s: (OUT, IN) -> IN) : Lens<IN, OUT>(g), Inj<OUT, IN> {
    @Suppress("UNCHECKED_CAST")
    fun <R : IN> put(v: OUT, target: R): R = s(v, target) as R
}

class C<X : Any> {
    fun <R : X> m(x: X): R = x as R
}

fun <T : Any> top(x: Any?): T = x as T
fun <V> nul(x: Any?): V = x as V
