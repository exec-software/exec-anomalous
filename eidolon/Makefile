.PHONY: check check-ny clean decode encode inspect sdk test

python ?= python3

check: test check-ny
	PYTHONPYCACHEPREFIX=build/pycache $(python) -m py_compile reference/*.py tests/*.py
	bash -n tools/refresh_ny_sdk.sh

test:
	PYTHONDONTWRITEBYTECODE=1 $(python) -m unittest discover -s tests -v

sdk:
	./tools/refresh_ny_sdk.sh

check-ny:
	test -x sdk/nycompiler
	test -x sdk/nyinterpreter
	NY_COMPILER=sdk/nycompiler NY_INTERPRETER=sdk/nyinterpreter \
		PYTHONDONTWRITEBYTECODE=1 $(python) -m unittest discover \
		-s tests -p 'test_ny_codec.py' -v

encode:
	@echo 'usage: python3 -m reference.cli encode OUTPUT.eidolon FRAME.ppm [...]'

decode:
	@echo 'usage: python3 -m reference.cli decode INPUT.eidolon OUTPUT_DIRECTORY'

inspect:
	@echo 'usage: python3 -m reference.cli inspect INPUT.eidolon'

clean:
	find reference tests -type d -name __pycache__ -prune -exec rm -rf {} +
