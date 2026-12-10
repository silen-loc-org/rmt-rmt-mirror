// `is`-prefixed property names keep their name as the getter name (JvmAbi.getterName); the setter drops the prefix (JvmAbi.setterName).
class Box(var isOn: Boolean)

val Box.isZero: Boolean get() = !isOn

val isTop: Boolean = true

var isFlag: Boolean = false

fun main() {
    val b = Box(false)
    println(b.isZero)
    b.isOn = true
    println(b.isOn)
    println(isTop)
    isFlag = true
    println(isFlag)
}
