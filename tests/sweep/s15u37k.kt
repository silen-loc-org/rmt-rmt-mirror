// `is`-prefixed property names: the getter keeps the name, the setter drops the prefix (JvmAbi.getterName, setterName).
class Switch(var isOn: Boolean, val isLocked: Boolean) {
    val isReady: Boolean get() = isOn && !isLocked
}

val Switch.isOff: Boolean get() = !isOn

val isGlobal: Boolean = true

var isCount: Int = 0

fun main() {
    val s = Switch(false, false)
    println(s.isOff)
    s.isOn = true
    println(s.isOn)
    println(s.isReady)
    println(s.isLocked)
    println(isGlobal)
    isCount += 2
    println(isCount)
}
