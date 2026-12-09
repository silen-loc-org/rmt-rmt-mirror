fun main() { val counter = run { var c = 0; { c += 1; c } }; counter(); counter(); println(counter()) }
