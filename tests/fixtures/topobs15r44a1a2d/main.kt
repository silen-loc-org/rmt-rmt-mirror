// Top-level `var`s delegated to `Delegates.observable` and `vetoable`, mixed with a `lazy` `val`: the delegates
// are created in the file facade's static initializer, which builds `$$delegatedProperties` first (the `lazy`
// one is not in it). Row 15r44a1a2d.
import kotlin.properties.Delegates

val fixed: Int by lazy { 4 }
var total: Int by Delegates.observable(0) { _, old, new -> println("total $old $new") }
var flag: Boolean by Delegates.vetoable(true) { _, _, new -> new }
var label: String by Delegates.vetoable("a") { _, _, new -> new.length < 4 }

fun main() {
    total = 5
    total = 6
    flag = false
    label = "bb"
    println("$total $flag $label $fixed")
}
