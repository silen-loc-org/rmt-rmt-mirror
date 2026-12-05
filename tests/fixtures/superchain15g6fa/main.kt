package p

interface Ext<in IN : Any, OUT> {
    fun get(target: IN): OUT
    fun <R : IN> set(target: R, value: OUT): R = target
}

interface Inj<OUT, in IN : Any> : Ext<IN, OUT>

open class Lens<in IN : Any, OUT>(private val g: (IN) -> OUT) : Ext<IN, OUT> {
    override fun get(target: IN): OUT = g(target)
}

open class Mid<in IN : Any, OUT>(g: (IN) -> OUT) : Lens<IN, OUT>(g)

class Deep<in IN : Any, OUT>(g: (IN) -> OUT) : Mid<IN, OUT>(g), Inj<OUT, IN>
